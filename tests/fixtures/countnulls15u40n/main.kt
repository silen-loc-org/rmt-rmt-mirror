fun countNulls(items: Collection<*>): Int = items.count { it == null }
fun countAll(items: Collection<Int>): Int = items.count { it > 0 }

fun main() {
    println(countNulls(listOf(1, null, null)))
    println(countAll(listOf(1, -2, 3)))
}
