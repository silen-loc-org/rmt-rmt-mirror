fun makeF(): (Int) -> Int = { it * 10 }

fun main() {
    val a = Array(3, makeF())
    println(a[1])
    val b = IntArray(3, makeF())
    println(b[2])
}
