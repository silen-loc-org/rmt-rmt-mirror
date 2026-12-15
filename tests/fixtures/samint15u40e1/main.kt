fun interface Predicate<T> {
    fun test(x: T): Boolean
}

fun interface Mapper<T> {
    fun map(x: T): Int
}

fun interface Reducer<A, T> {
    fun reduce(acc: A, x: T): A
}

fun <T> filterWith(xs: List<T>, p: Predicate<T>): List<T> {
    val out = ArrayList<T>()
    for (x in xs) if (p.test(x)) out.add(x)
    return out
}

fun <T> app(xs: List<T>, m: Mapper<T>): List<Int> = xs.map { m.map(it) }

fun <A, T> fold2(items: List<T>, init: A, r: Reducer<A, T>): A {
    var acc = init
    for (x in items) acc = r.reduce(acc, x)
    return acc
}

fun main() {
    val nums = listOf(1, 5, 7)
    println(filterWith(nums) { it > 4 })
    println(filterWith(nums, Predicate<Int> { it % 2 == 1 }))
    println(app(nums) { it * 2 })
    println(fold2(nums, 0) { acc, x -> acc + x })
    println(fold2(listOf(2L, 3L), 1L) { acc, x -> acc * x })
    println(fold2(listOf('a', 'b'), "") { acc, c -> acc + c })
    println(fold2(listOf<Int?>(1, null, 3), 0) { acc, x -> acc + (x ?: 10) })
    val longs = listOf(1L, 5L, 7L)
    println(filterWith(longs) { it > 4L })
}
