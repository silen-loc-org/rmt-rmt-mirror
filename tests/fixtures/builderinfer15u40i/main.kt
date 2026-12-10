class Level(val n: Long)

fun main() {
    val built = buildList { add(Level(9L)); add(Level(10L)) }
    println(built.map { it.n + 1 })
    val nums = buildList { add(1); add(2) }
    println(nums.sum())
    val m = buildMap { put("a", 1); put("b", 2) }
    println(m)
    val s = buildList { add("x"); add("yy") }
    println(s.map { it.length })
    val cap = buildList(3) { add(4L); add(5L) }
    println(cap.sum())
    val pairs = buildMap { put(2L, "one") }
    println(pairs)
}
