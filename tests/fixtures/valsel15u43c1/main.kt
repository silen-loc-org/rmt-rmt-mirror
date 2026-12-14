@JvmInline
value class UserId(val raw: Long)

@JvmInline
value class Slot(val raw: Int)

@JvmInline
value class Name(val s: String)

fun main() {
    val ada = UserId(1L)
    val bob = UserId(42L)
    val counts = HashMap<UserId, Int>()
    counts[ada] = 1
    counts[bob] = 2
    println(counts.keys.sortedBy { it.raw })

    val slots = HashMap<Slot, Int>()
    slots[Slot(3)] = 1
    slots[Slot(2)] = 2
    println(slots.keys.sortedByDescending { it.raw })

    val names = HashMap<Name, Int>()
    names[Name("b")] = 1
    names[Name("a")] = 2
    println(names.keys.sortedBy { it.s })
}
