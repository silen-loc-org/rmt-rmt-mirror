// Row 15u35d2aaa: an `@InlineOnly` body (`Map.maxByOrNull`, `Map.maxOf`) that inlines a non-InlineOnly
// function drops that function's `$i$f$` marker, so the body's later locals take the slot.
fun counted(): Int {
    var total = 0
    for (c in "hh") {
        val s = c.code
        total += s
    }
    val counts = mutableMapOf<Int, Int>()
    counts[1] = 4
    counts[2] = 9
    println(counts.maxByOrNull { it.value }?.key)
    return total
}

fun twice(): Int {
    val counts = mutableMapOf<Int, Int>()
    counts[3] = 2
    println(counts.maxByOrNull { it.value }?.value)
    println(counts.maxByOrNull { it.value }?.value)
    return counts.size
}

fun values(): Int {
    val counts = mutableMapOf<Int, Int>()
    counts[5] = 7
    println(counts.values.maxByOrNull { it } ?: 0)
    println(counts.maxByOrNull { it.value }?.key)
    return counts.size
}

fun maxOfMap(): Int {
    val counts = mutableMapOf<Int, Int>()
    counts[6] = 8
    val top = counts.maxOf { it.value }
    return top + counts.size
}

fun listMax(): Int {
    val names = listOf(3, 9, 4)
    println(names.maxByOrNull { it })
    return names.size
}

fun allAfterLoop(): Boolean {
    var n = 0
    for (c in "xy") {
        n += c.code
    }
    val names = listOf("a", "b")
    return names.all { it == "a" } && n > 0
}

fun main() {
    println(counted())
    println(twice())
    println(values())
    println(maxOfMap())
    println(listMax())
    println(allAfterLoop())
}
