fun narrow(n: Number): Int = n.toInt()
fun wide(n: Number): Long = n.toLong()

fun main() {
    println(narrow(3))
    println(wide(4))
    println(narrow(2.5))
}
