#!/usr/bin/env nix-shell
#! nix-shell -p "haskellPackages.ghcWithPackages (p: [p.shh p.async])" -i runghc
{- cabal:
    build-depends:
        base, bytestring, directory, shh, async
-}

{- Copyright (c) 2027 Nikita Sorokovikov nikita@dfns.co

Permission is hereby granted, free of charge, to any person obtaining a copy of
this software and associated documentation files (the " Software"), to deal in
the Software without restriction, including without limitation on the rights to
use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies
of the Software, and to permit persons to whom the Software is furnished to do
so, subject to the following conditions:

The above copyright notice and this permission notice (including the next
paragraph) shall be included in all copies or substantial portions of the
Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
-}

{-# LANGUAGE OverloadedStrings #-}
{-# LANGUAGE ExtendedDefaultRules #-}

import Shh
import Control.Concurrent (threadDelay)
import Control.Concurrent.Async (withAsync, wait, forConcurrently)
import Control.Monad (forM_, when)
import Data.ByteString.Lazy.Char8 (pack)
import System.Environment (getArgs)
import System.Directory (doesDirectoryExist, removeDirectoryRecursive, createDirectoryIfMissing, listDirectory)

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
    forM_ ([2, 3] <> [5, 10 .. 95] <> [100, 200 .. 1000]) $ \t -> do
        -- generate keys
        let n = 1000
        putStrLn $ "Running for n=" <> show n <> ", t=" <> show t
        tempKeysExists <- doesDirectoryExist "temp-keys"
        when tempKeysExists $ removeDirectoryRecursive "temp-keys"
        createDirectoryIfMissing True "temp-keys"
        exe benchmark "keygen" (show n) (show t)
        keys <- pure . take t . map ("temp-keys/" <>) . filter (/= "public.json") =<< listDirectory "temp-keys"
        -- run protocol
        let output = case csvType of
                Left dirname -> Truncate . pack $ dirname <> "/t=" <> padTo 4 (show t) <> ".csv"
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
