#!/usr/bin/env nix-shell
#! nix-shell -p "haskellPackages.ghcWithPackages (p: [p.shh p.async])" -i runghc
{- cabal:
    build-depends:
        base, bytestring, directory, shh, async
-}

{-# LANGUAGE OverloadedStrings #-}
{-# LANGUAGE ExtendedDefaultRules #-}

import Shh
import Control.Concurrent (threadDelay)
import Control.Concurrent.Async (withAsync, wait, forConcurrently)
import Control.Monad (forM_)
import Data.ByteString.Lazy.Char8 (pack)
import System.Environment (getArgs)
import System.Directory (removeDirectoryRecursive, createDirectoryIfMissing, listDirectory)

benchmark = "./target/release/frost-online-benchmark"

main = do
    args <- getArgs
    let deviate = case args of
            [_, "--deviate"] -> True
            _ -> False
    let (subcommand, csvType) = case args of
            (cmd@"coord-delay"):_ | deviate   -> (cmd, Left "coordinator-measurements-deviate")
                                  | otherwise -> (cmd, Left "coordinator-measurements")
            [cmd@"party-delay"] -> (cmd, Left "party-measurements")
            [cmd@"transfer"] -> (cmd, Right ("network-size.csv", "t,avg_bytes_sent,bytes_sent_stddev,avg_bytes_received,bytes_received_stddev\n"))
            [cmd@"memory"] -> (cmd, Right ("max-memory.csv", "t,avg_bytes_allocated,bytes_allocated_stddev\n"))
            _ -> error "Subcommands: coord-delay party-delay transfer memory"
    case csvType of
        Left dirname -> createDirectoryIfMissing True dirname
        Right (filename, header) -> writeFile filename header
    forM_ ([3, 5 .. 101] <> [200, 300 .. 1000]) $ \n -> do
        -- generate keys
        let t = n `div` 2 + 1
        putStrLn $ "Running for n=" <> show n <> ", t=" <> show t
        removeDirectoryRecursive "temp-keys"
        createDirectoryIfMissing True "temp-keys"
        exe benchmark "keygen" (show n) (show t)
        keys <- listDirectory "temp-keys" >>= pure . take t . map ("temp-keys/" <>) . filter (/= "public.json")
        -- run protocol
        let output = case csvType of
                Left dirname -> Truncate . pack $ dirname <> "/n=" <> padTo 4 (show n) <> "t=" <> show t <> ".csv"
                Right (filename, _) -> Append . pack $ filename
        let runCoordinator = exe benchmark "coordinator" subcommand (show t) &> output >> pure ()
        withAsync runCoordinator $ \c -> do
            -- wait some time for server to start
            threadDelay 2000
            forConcurrently (zip keys (deviate : repeat False)) $ \(key, partyDeviates) ->
                let execution = if partyDeviates
                    then exe benchmark "party" key "--deviate"
                    else exe benchmark "party" key
                in execution |!> prefixLines (pack key <> "| ")
            wait c

padTo n s = replicate (n - length s) '0' <> s
