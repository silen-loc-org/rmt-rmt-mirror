// Array<T> versus IntArray: generic code over boxed arrays, primitive arrays and their conversions.
@JvmInline
value class Tag(val name: String)

fun <T> firstTwo(a: Array<T>): List<T> = a.take(2)

fun <T : Comparable<T>> largest(a: Array<T>): T? {
    if (a.isEmpty()) return null
    var best = a[0]
    for (x in a) if (x > best) best = x
    return best
}

fun sumInts(a: IntArray): Int {
    var total = 0
    for (x in a) total += x
    return total
}

fun scaleAll(a: IntArray, k: Int): IntArray = IntArray(a.size) { a[it] * k }

@Suppress("UNCHECKED_CAST")
fun <T> interleave(a: Array<T>, b: Array<T>): Array<T?> {
    val out = arrayOfNulls<Any?>(a.size + b.size)
    for (i in a.indices) {
        out[2 * i] = a[i]
        if (i < b.size) out[2 * i + 1] = b[i]
    }
    return out as Array<T?>
}

fun main() {
    val tags = arrayOf(Tag("x"), Tag("y"), Tag("z"))
    println(firstTwo(tags))
    println(tags.toList())
    println(tags.map { it.name })
    val strings = arrayOf("pear", "apple", "fig")
    println(firstTwo(strings))
    println(largest(strings))
    println(largest(arrayOf(3, 11, 7)))
    println(largest(arrayOf<Long>()))
    println(largest(arrayOf('m', 'a')))

    val prim = intArrayOf(4, 5, 6)
    println(prim.toList())
    println(prim.contentToString())
    println(sumInts(prim))
    println(sumInts(scaleAll(prim, 3)))
    println(scaleAll(prim, -1).toList())
    val boxedInts: Array<Int> = prim.toTypedArray()
    println(boxedInts.contentToString())
    println(boxedInts.sum())
    println(largest(boxedInts))
    println(boxedInts.toIntArray().contentEquals(prim))
    println(firstTwo(boxedInts))

    val longs = longArrayOf(1L, 2L)
    println(longs.sum())
    println(longs.toTypedArray().toList())
    val doubles = doubleArrayOf(0.5, 1.5)
    println(doubles.max())
    println(doubles.toList())
    val bools = BooleanArray(3) { it % 2 == 0 }
    println(bools.toList())
    val chars = charArrayOf('a', 'b')
    println(chars.concatToString())
    println(chars.toList())

    val nullable: Array<String?> = arrayOf("p", null, "q")
    println(nullable.toList())
    println(firstTwo(nullable))
    println(nullable.filterNotNull().size)
    println(interleave(arrayOf(1, 2), arrayOf(10, 20, 30)).toList())
    println(interleave(tags, arrayOf(Tag("w"))).toList())
    val empty = arrayOfNulls<Tag>(2)
    println(empty.toList())
    println(empty.size)
    val nested = arrayOf(intArrayOf(1, 2), intArrayOf(3))
    println(nested.sumOf { sumInts(it) })
    println(nested.map { it.toList() })
    val objs: Array<Any> = arrayOf(1, "s", Tag("t"), 2.0)
    println(objs.toList())
    println(objs.filterIsInstance<Tag>())
    println(objs.indexOfFirst { it is String })
}
