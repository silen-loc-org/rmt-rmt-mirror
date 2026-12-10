// A value class that implements Comparable<Self>: the boxed class is Comparable, and generic code (sorting,
// TreeSet, a bounded type parameter) compares it through the compareTo(Object) bridge.
@JvmInline
value class Priority(val level: Int) : Comparable<Priority> {
    override fun compareTo(other: Priority): Int = level.compareTo(other.level)
}

@JvmInline
value class Word(val text: String) : Comparable<Word> {
    override fun compareTo(other: Word): Int = text.length - other.text.length
}

fun <T : Comparable<T>> sortedCount(xs: List<T>, pivot: T): Int = xs.count { it < pivot }

fun compareAny(a: Comparable<Priority>, b: Priority): String = if (a < b) "less" else "not less"

fun main() {
    val p = Priority(2)
    val q = Priority(9)
    println(p < q)
    println(p.compareTo(q))
    println(compareAny(p, q))
    println(compareAny(q, p))
    println(listOf(q, p, Priority(5)).sorted())
    println(listOf(Word("ccc"), Word("a"), Word("bb")).sorted())
    println(sortedCount(listOf(Priority(1), Priority(4), Priority(7)), Priority(5)))
    println(sortedCount(listOf(Word("x"), Word("xyz")), Word("ab")))
    val set = java.util.TreeSet<Priority>()
    set.add(Priority(3))
    set.add(Priority(1))
    set.add(Priority(3))
    println(set.size)
    println(listOf(Priority(8), Priority(6)).sortedDescending().size)
}
