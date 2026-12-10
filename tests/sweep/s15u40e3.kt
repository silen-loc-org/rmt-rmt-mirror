fun interface Predicate<T> {
    fun test(x: T): Boolean
}
fun <T> filterWith(items: List<T>, p: Predicate<T>): List<T> {
    val out = ArrayList<T>()
    for (x in items) if (p.test(x)) out.add(x)
    return out
}
fun main() {
    val nums = listOf(1, 5, 7)
    println(filterWith(nums) { it > 4 })
}
