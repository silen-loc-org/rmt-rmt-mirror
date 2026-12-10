// Custom keys in hash and tree maps: equals/hashCode by hand, compareTo ordering, getOrPut, compute and merge.
import java.util.TreeMap

class Coord(val row: Int, val col: Int) : Comparable<Coord> {
    override fun equals(other: Any?): Boolean {
        if (this === other) return true
        if (other !is Coord) return false
        return row == other.row && col == other.col
    }

    override fun hashCode(): Int = 31 * row + col

    override fun compareTo(other: Coord): Int =
        if (row != other.row) row.compareTo(other.row) else col.compareTo(other.col)

    override fun toString(): String = "($row,$col)"
}

class Index {
    private val postings = TreeMap<String, MutableSet<Int>>()
    private val hits = HashMap<Coord, Int>()

    fun add(word: String, doc: Int) {
        postings.getOrPut(word) { sortedSetOf<Int>() }.add(doc)
    }

    fun docs(word: String): Set<Int> = postings[word] ?: emptySet()

    fun touch(c: Coord) {
        hits.compute(c) { _, old -> if (old == null) 1 else old + 1 }
    }

    fun hitsAt(c: Coord): Int = hits[c] ?: 0

    fun firstWord(): String? = postings.firstKey()

    fun prefixed(p: String): List<String> = postings.subMap(p, p + "￿").keys.toList()
}

fun main() {
    val idx = Index()
    val docs = listOf("the quick fox", "the lazy dog", "quick dog runs")
    for ((i, d) in docs.withIndex()) {
        for (w in d.split(" ")) idx.add(w, i)
    }
    println(idx.docs("the"))
    println(idx.docs("dog"))
    println(idx.docs("cat"))
    println(idx.firstWord())
    println(idx.prefixed("qu"))
    val a = Coord(1, 2)
    val b = Coord(1, 2)
    println(a == b)
    println(a === b)
    println(a.hashCode() == b.hashCode())
    repeat(3) { idx.touch(a) }
    idx.touch(Coord(0, 0))
    println(idx.hitsAt(b))
    println(idx.hitsAt(Coord(9, 9)))
    val ordered = TreeMap<Coord, String>()
    ordered[Coord(2, 0)] = "c"
    ordered[Coord(0, 5)] = "a"
    ordered[Coord(1, 1)] = "b"
    println(ordered.values.toList())
    println(ordered.firstKey())
    println(ordered.headMap(Coord(1, 1)).size)
    val set = hashSetOf(Coord(3, 3), Coord(3, 3), Coord(4, 4))
    println(set.size)
    println(set.contains(Coord(4, 4)))
    val merged = HashMap<String, Int>()
    for (w in listOf("a", "b", "a")) merged.merge(w, 1) { x, y -> x + y }
    println(merged.toSortedMap())
}
