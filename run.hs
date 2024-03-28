#!/usr/bin/env nix-shell
#! nix-shell -p "haskellPackages.ghcWithPackages (p: with p; [shh async])" -i runghc

{-# LANGUAGE OverloadedStrings #-}
{-# LANGUAGE ExtendedDefaultRules #-}

import Shh
import Control.Concurrent (threadDelay)
import Control.Concurrent.Async (withAsync, wait, forConcurrently)
import Control.Monad (forM_)
import Data.ByteString.Lazy.Char8 (pack)
import System.Directory (listDirectory)

benchmark = "./target/release/frost-online-benchmark"

main = do
    writeFile "network-size.csv" "t,avg_bytes_sent,avg_bytes_recvd\n"
    forM_ [3, 5 .. 101] $ \n -> do
        -- generate keys
        let t = n `div` 2 + 1
        putStrLn $ "Running for n=" <> show n <> ", t=" <> show t
        exe benchmark "keygen" (show n) (show t)
        keys <- listDirectory "temp-keys" >>= pure . take t . map ("temp-keys/" <>) . filter (/= "public.json")
        -- run protocol
        let output = Append "network-size.csv"
        let runCoordinator = exe benchmark "coordinator" (show t) &> output >> pure ()
        withAsync runCoordinator $ \c -> do
            -- wait some time for server to start
            threadDelay 2000
            forConcurrently keys $ \key ->
                exe benchmark "party" key |!> prefixLines (pack key <> "| ")
            wait c
