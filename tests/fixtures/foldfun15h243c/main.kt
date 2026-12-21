fun compose(fs: Array<(Int) -> Int>): (Int) -> Int = fs.fold({ x: Int -> x }) { acc, g -> { x -> g(acc(x)) } }

fun main() {
    val fs: Array<(Int) -> Int> = arrayOf({ x: Int -> x + 1 }, { x: Int -> x * 10 }, { x: Int -> x - 3 })
    val f = compose(fs)
    println(f(0))
    println(f(4))
}
