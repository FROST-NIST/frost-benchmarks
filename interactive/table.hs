#!/usr/bin/env nix-shell
#! nix-shell -p ghc -i runghc
{- cabal:
    build-depends:
        base
-}

{-# LANGUAGE LambdaCase #-}

import Control.Monad (forM_, when)
import Numeric (showFFloat)
import System.Environment (getArgs)
import System.IO (hPutStrLn, stderr)

main = getArgs >>= \case
    ["time"] -> renderTime
    ["memory"] -> renderMemory
    ["transfer"] -> renderTransfer
    _ -> ePutStrLn "Available subcommands: time memory transfer"

renderMemory = do
    ePutStrLn "Reading ./max-memory.csv"
    (_header:measurements) <- readCsv "max-memory.csv"

    -- TODO: unify with non-interactive ["2", "10", "100", "1024"]
    let valuesStr = findVals ["2", "5", "10", "15", "50", "101", "501"] measurements
    -- We skip stddev as it's always zero
    let values =
            [ (t, read alloc :: Double)
            | [t, alloc, _stddev] <- valuesStr
            ]

    putStrLn "\\begin{longtable}[]{@{}ll@{}}"
    putStrLn "  \\toprule\\noalign{}"
    putStrLn "  t & max heap size\\\\"
    putStrLn "  \\midrule\\noalign{}"
    putStrLn "  \\endhead"
    putStrLn "  \\bottomrule\\noalign{}"
    putStrLn "  \\endlastfoot"

    forM_ values $ \(t, avgBytesAllocated) ->
        putStrLn $ "  "
            <> t
            <> " & "
            <> showDouble (avgBytesAllocated / 1024) <> " KiB"
            <> " \\\\"

    putStrLn "\\end{longtable}"

renderTransfer = do
    ePutStrLn "Reading ./network-size.csv"
    (_header:measurements) <- readCsv "network-size.csv"

    -- TODO: unify with non-interactive ["2", "10", "100", "1024"]
    let valuesStr = findVals ["2", "5", "10", "50", "501"] measurements
    -- We skip stddev as it's always zero
    let values =
            [ (t, read sent :: Double, read recvd :: Double)
            | [t, sent, _stddev1, recvd, _stddev2] <- valuesStr
            ]
    putStrLn "\\begin{longtable}[]{@{}lll@{}}"
    putStrLn "  \\toprule\\noalign{}"
    putStrLn "  t & data sent & data received \\\\"
    putStrLn "  \\midrule\\noalign{}"
    putStrLn "  \\endhead"
    putStrLn "  \\bottomrule\\noalign{}"
    putStrLn "  \\endlastfoot"

    forM_ values $ \(t, avgBytesSent, avgBytesReceived) ->
        putStrLn $ "  "
            <> t
            <> " & "
            <> showDouble (avgBytesSent / 1024) <> " KiB"
            <> " & "
            <> showDouble (avgBytesReceived / 1024) <> " KiB"
            <> " \\\\"

    putStrLn "\\end{longtable}"

renderTime = do
    -- something harder because all csv-s are in different files
    let readMeasurement filename = do
            ePutStrLn $ "Reading " <> filename
            (_header:measurements) <- readCsv filename
            let valuesStr = findVals ["5", "10", "100", "1000"] measurements
            pure
                [ (ping, read time :: Double, read stddev :: Double)
                | [ping, time, stddev] <- valuesStr
                ]

    putStrLn "\\begin{longtable}[]{@{}lllll@{}}"
    putStrLn "  \\toprule\\noalign{}"
    putStrLn "  t & ping & time (on party) & time (on coordinator) & time (with corrupted) \\\\"
    putStrLn "  \\midrule\\noalign{}"
    putStrLn "  \\endhead"
    putStrLn "  \\bottomrule\\noalign{}"
    putStrLn "  \\endlastfoot"

    let ts = [(2, "n=0003t=2"), (5, "n=0009t=5"), (10, "n=0019t=10"), (50, "n=0099t=50"), (501, "n=1000t=501")]
    let lastT = fst . last $ ts
    forM_ ts $ \(t, name) -> do
        party <- readMeasurement $ "party-measurements/" <> name <> ".csv"
        coord <- readMeasurement $ "coordinator-measurements/" <> name <> ".csv"
        deviant <- readMeasurement $ "coordinator-measurements-deviate/" <> name <> ".csv"
        let all = zipWith3
                (\(ping, time1, stddev1) (_, time2, stddev2) (_, time3, stddev3)
                    -> (ping, time1, stddev1, time2, stddev2, time3, stddev3)
                )
                party coord deviant
        forM_ all $ \(ping, time1, stddev1, time2, stddev2, time3, stddev3) ->
            putStrLn $ "  "
                <> show t
                <> " & "
                <> ping
                <> " & "
                <> showDouble time1 <> "ms"
                <> showStddev stddev1
                <> " & "
                <> showDouble time2 <> "ms"
                <> showStddev stddev2
                <> " & "
                <> showDouble time3 <> "ms"
                <> showStddev stddev3
                <> " \\\\"
        when (t /= lastT) $
            -- Insert line break between sections. Don't insert after last
            putStrLn "  \\\\"
    putStrLn "\\end{longtable}"


readCsv :: FilePath -> IO [[String]]
readCsv path = map (splitBy ',') . lines <$> readFile path
    where
        splitBy _ [] = []
        splitBy char xs =
            let (i, t) = span (/= char) xs
            in i : splitBy char (drop 1 t)

ePutStrLn = hPutStrLn stderr

-- | Linear search for multiple keys
findVals :: [String] -> [[String]] -> [[String]]
findVals keys = filter $ \case
    [] -> False
    (key:_vals) -> key `elem` keys

-- | Show with maximium of two digits after comma
showDouble :: Double -> String
showDouble x = stripZeroes $ showFFloat (Just 2) x ""
    -- the docs lied and the part after comma is always shows. So strip it by hand
    where
        stripZeroes xs = case span (/= '.') xs of
            (whole, ".00") -> whole
            _ -> xs

showStddev x
    | x < 0.01  = ""
    | otherwise  = " ± " <> showDouble x <> "ms"
