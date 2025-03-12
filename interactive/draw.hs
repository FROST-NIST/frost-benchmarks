#!/usr/bin/env nix-shell
#! nix-shell -p "haskellPackages.ghcWithPackages (p: with p; [Chart Chart-cairo])" -i runghc

import Control.Monad (forM_)
import Data.List (sort)
import Graphics.Rendering.Chart.Easy
import Graphics.Rendering.Chart.Backend.Cairo (toFile, fo_size)
import System.Environment (getArgs)
import System.Directory (listDirectory, doesFileExist)
import System.FilePath (dropExtension)

main = do
    args <- getArgs
    let (input, title, x_name, y_name) = case args of
            [name@"coordinator-measurements"] ->
                ( name
                , "Protocol runtime measured by coordinator"
                , "simulated network delay (ms)"
                , "measured time (ms)"
                )
            [name@"party-measurements"] ->
                ( name
                , "Protocol runtime measured by parties, average"
                , "simulated network delay (ms)"
                , "measured time (ms)"
                )
            [name@"max-memory.csv"] ->
                ( name
                , "Maximum memory used by parties, average"
                , "parties in signing (amount)"
                , "allocation (bytes)"
                )
            [name@"network-size.csv"] ->
                ( name
                , "Data transferred between parties"
                , "parties in signing (amount)"
                , "transferred (bytes)"
                )
            [name] ->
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
                        points2 = [(read t :: Int, read y2 :: Double) | [t, _, _, y2, _] <- measurements]
                    in do
                        plot $ line m1 [points1]
                        plot $ line m2 [points2]
                [_, m, s] -> pure $
                    let points = [(read t :: Int, read y :: Double) | [t, y, _] <- measurements]
                        errors = [symErrPoint (read t :: Int) (read y :: Double) 0 (read s :: Double) | [t, y, s] <- measurements]
                    in do
                        plot $ line m [points]
                        plot . liftEC $ plot_errbars_values .= errors
        else do
            files <- take 10 . sort <$> listDirectory input
            measurements <- traverse
                -- drop csv header
                (fmap (drop 1) . readCsv . ((input <> "/") <>))
                files
            pure $ forM_ (zip measurements files) $ \(datas, filename) ->
                let points = [(read x :: Int, read y :: Double) | [x, y, _s] <- datas]
                in plot $ line filename [points]

    let output = dropExtension input <> ".png"
    let fopts = def & fo_size .~ (1000, 1000)
    toFile fopts output $ do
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
