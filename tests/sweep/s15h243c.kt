fun compose(fs: Array<(Int) -> Int>): (Int) -> Int = fs.fold({ x: Int -> x }) { acc, g -> { x -> g(acc(x)) } }

fun composeVar(vararg fs: (Int) -> Int): (Int) -> Int = fs.fold({ x: Int -> x }) { acc, g -> { x -> g(acc(x)) } }

fun composeSwap(fs: Array<(Int) -> Int>): (Int) -> Int = fs.fold({ x: Int -> x }) { acc, g -> { x -> acc(g(x)) } }

fun composeVal(fs: Array<(Int) -> Int>): (Int) -> Int {
    val id: (Int) -> Int = { x: Int -> x }
    return fs.fold(id) { acc, g -> { x -> g(acc(x)) } }
}

fun main() {
    val fs: Array<(Int) -> Int> = arrayOf({ x: Int -> x + 1 }, { x: Int -> x * 10 }, { x: Int -> x - 3 })
    println(compose(fs)(0))
    println(compose(fs)(4))
    println(composeVar({ x: Int -> x + 1 }, { x: Int -> x * 10 }, { x: Int -> x - 3 })(4))
    println(composeSwap(fs)(4))
    println(composeVal(fs)(4))
    println(composeVal(arrayOf())(9))
}
