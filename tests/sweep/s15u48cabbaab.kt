// Spread copies of a local array into generic and erased vararg parameters: the copy is cast only when the callee's erased element is not Object.
fun <T> count(vararg x: T): Int = x.size

fun anyCount(vararg x: Any): Int = x.size

fun csCount(vararg x: CharSequence): Int = x.size

fun <T : CharSequence> boundCount(vararg x: T): Int = x.size

fun main() {
    val words = arrayOf("x", "y", "z")
    println(count(*words))
    println(anyCount(*words))
    println(csCount(*words))
    println(boundCount(*words))
    println(listOf(*words).size)
    println(setOf(*arrayOf("x", "y", "x")).size)
    println(mutableListOf(*words).size)
    println(arrayListOf(*words).joinToString("-"))
    println(mutableSetOf(*arrayOf("p", "q")).size)
    println(listOf(*arrayOf(arrayOf("a"), arrayOf("b", "c"))).size)
    println(listOf(*arrayOf<Int>()).size)
    println(listOf(*arrayOf(1, 2, 3)).sum())
}
