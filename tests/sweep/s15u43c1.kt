// Value classes over Long, Int and String as keys of a HashMap, read through `keys` by sortedBy, sortedByDescending
// and compareBy, with a property read and a whole-value selector.
@JvmInline
value class UserId(val raw: Long)

@JvmInline
value class Slot(val raw: Int)

@JvmInline
value class Name(val s: String)

@JvmInline
value class Score(val v: Long) : Comparable<Score> {
    override fun compareTo(other: Score): Int = v.compareTo(other.v)
}

class Row(val id: UserId, val label: String)

fun main() {
    val ada = UserId(1L)
    val bob = UserId(42L)
    val counts = HashMap<UserId, Int>()
    counts[ada] = 1
    counts[bob] = 2
    println(counts.keys.sortedBy { it.raw })
    println(counts.keys.sortedByDescending { it.raw * 2 })
    println(counts.keys.sortedWith(compareBy { it.raw }).map { it.raw })

    val slots = HashMap<Slot, String>()
    slots[Slot(3)] = "c"
    slots[Slot(2)] = "b"
    println(slots.keys.sortedBy { it.raw })

    val names = LinkedHashMap<Name, Int>()
    names[Name("b")] = 1
    names[Name("a")] = 2
    println(names.keys.sortedBy { it.s })

    val scores = HashMap<Score, Int>()
    scores[Score(5L)] = 1
    scores[Score(-1L)] = 2
    println(scores.keys.sortedBy { it })
    println(scores.keys.sortedBy { it.v })

    val rows = listOf(Row(bob, "b"), Row(ada, "a"))
    println(rows.sortedBy { it.id.raw }.map { it.label })
}
