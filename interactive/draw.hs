#!/usr/bin/env nix-shell
#! nix-shell -p "haskellPackages.ghcWithPackages (p: with p; [Chart Chart-cairo])" -i runghc
{- cabal:
    build-depends:
        base, directory, filepath, Chart, Chart-cairo
-}

import Control.Monad (forM_, when)
import Data.List (isPrefixOf, sort)
import Graphics.Rendering.Chart.Easy
import Graphics.Rendering.Chart.Backend.Cairo (toFile, fo_size, fo_format, FileFormat(SVG))
import System.Environment (getArgs)
import System.Directory (listDirectory, doesFileExist)
import System.FilePath (dropExtension)

main = do
    args <- getArgs
    let (input, title, x_name, y_name) = case args of
            [name]
                | "coordinator-measurements" `isPrefixOf` name ->
                ( name
                , "Protocol runtime measured by coordinator"
                , "simulated network delay (ms)"
                , "measured time (ms)"
                )
                | "party-measurements" `isPrefixOf` name ->
                ( name
                , "Protocol runtime measured by parties, average"
                , "simulated network delay (ms)"
                , "measured time (ms)"
                )
                | "max-memory" `isPrefixOf` name ->
                ( name
                , "Maximum memory used by parties, average"
                , "parties in signing (amount)"
                , "allocation (bytes)"
                )
                | "network-size" `isPrefixOf` name ->
                ( name
                , "Data transferred between parties"
                , "parties in signing (amount)"
                , "transferred (bytes)"
                )
                | otherwise ->
                ( name
                , "Protocol runtime"
                , "simulated network delay (ms)"
                , "measured time (ms)"
                )

    isFile <- doesFileExist input
    drawCommands <- if isFile
        then do
            (header:measurements) <- readCsv input
            case header of
                [_, m1, _s1, m2, _s2] -> pure $
                    let points1 = [(read t :: Int, read y1 :: Double) | [t, y1, _, _, _] <- measurements]
                        errors1 = [symErrPoint (read t :: Int) (read y1 :: Double) 0 (read s1 :: Double) | [t, y1, s1, _, _] <- measurements]
                        points2 = [(read t :: Int, read y2 :: Double) | [t, _, _, y2, _] <- measurements]
                        errors2 = [symErrPoint (read t :: Int) (read y2 :: Double) 0 (read s2 :: Double) | [t, _, _, y2, s2] <- measurements]
                    in do
                        plot $ line m1 [points1]
                        plot $ line m2 [points2]
                        -- don't plot errors as they are zero anyways
                        -- plot . liftEC $ plot_errbars_values .= errors1
                        -- plot . liftEC $ plot_errbars_values .= errors2
                [_, m, s] -> pure $
                    let points = [(read t :: Int, read y :: Double) | [t, y, _] <- measurements]
                        errors = [symErrPoint (read t :: Int) (read y :: Double) 0 (read s :: Double) | [t, y, s] <- measurements]
                    in do
                        plot $ line m [points]
                        -- don't plot errors as they are zero anyways
                        -- plot . liftEC $ plot_errbars_values .= errors
        else do
            files <- sparseish 20 4 . sort <$> listDirectory input
            measurements <- traverse
                -- drop csv header
                (fmap (drop 1) . readCsv . ((input <> "/") <>))
                files
            pure $ forM_ (zip measurements files) $ \(datas, filename) ->
                let points = [(read x :: Int, read y :: Double) | [x, y, _s] <- datas]
                    errors = [symErrPoint (read t :: Int) (read y :: Double) 0 (read s :: Double) | [t, y, s] <- datas, read s >= (50 :: Double)]
                in do
                    plot $ line filename [points]
                    plot . liftEC $ plot_errbars_values .= errors

    let output = dropExtension input <> ".svg"
    let fopts = def & fo_size .~ (1000, 1000) & fo_format .~ SVG
    toFile fopts output $ do
        setColors $ cycle (map opaque [blue,green,red,orange,violet,brown,navy,thistle])
        layout_all_font_styles . font_size .= 14
        layout_title .= title
        layout_x_axis . laxis_title .= x_name
        layout_y_axis . laxis_title .= y_name

        drawCommands

readCsv :: FilePath -> IO [[String]]
readCsv path = map (splitBy ',') . lines <$> readFile path
    where
        splitBy _ [] = []
        splitBy char xs =
            let (i, t) = span (/= char) xs
            in i : splitBy char (drop 1 t)

sparse :: Int -> [a] -> [a]
sparse gap = go 0 where
    go _ [] = []
    go 0 (x:xs) = x : go gap xs
    go n xs = go 0 $ drop (gap - 1) xs

sparseish :: Int -> Int -> [a] -> [a]
sparseish initialGap delta = go 0 initialGap where
    go _ _ [] = []
    go 0 gap (x:xs) = x : go gap (gap - delta) xs
    go n gap xs = go 0 gap $ drop (gap - 1) xs
