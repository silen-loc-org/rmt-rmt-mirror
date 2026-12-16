// Spread arguments into overloaded library calls: only the vararg overload takes a spread.
fun sum(vararg xs: Int): Int {
    var t = 0
    for (x in xs) t += x
    return t
}

fun one(x: Int): Int = x * 100

fun tag(x: Any?): String = "one:$x"

fun tag(vararg xs: String): String = "many:${xs.size}"

fun main() {
    val words = arrayOf("x", "y", "z")
    println(listOf(*words).size)
    println(setOf(*arrayOf("x", "y", "x")).size)
    println(mutableListOf(*words).size)
    println(arrayListOf(*words).size)
    println(mutableSetOf(*arrayOf("p", "q")).size)
    println(listOf(*arrayOf(arrayOf("a"), arrayOf("b", "c"))).size)
    println(listOf(*arrayOf<Int>()).size)
    println(listOf(*arrayOf(1, 2, 3)).sum())
    println(sum(*intArrayOf(4, 5, 6)))
    println(one(7))
    println(tag(*arrayOf("s", "t")))
    println(maxOf(3, 9))
}
