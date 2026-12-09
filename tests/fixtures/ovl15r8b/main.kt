@JvmOverloads fun f(a: Int, b: Int = 2, c: String = "x"): Int = if (a > b) a else b + c.length

class Box {
    @JvmOverloads fun pick(a: Int, b: Int = 3): Int = if (a > b) a else b
}

class Pair2 @JvmOverloads constructor(val x: Int, val y: Int = 5)

@JvmOverloads fun blk(a: Int, b: Int = 1): Int {
    val s = a + b
    return s * 2
}

fun main() {
    println(f(1))
    println(Box().pick(4))
    println(Pair2(1).y)
    println(blk(2))
}
