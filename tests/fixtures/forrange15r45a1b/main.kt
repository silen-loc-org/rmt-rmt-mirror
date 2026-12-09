// An empty constant reversed progression: kotlinc writes no loop, only a `nop` on the loop's line.
fun emptyReversed(): Int {
    var t = 0
    for (i in (0..-3).reversed()) t += i
    return t
}

fun emptyReversedAround() {
    print("a")
    for (i in (5..4).reversed()) print(i)
    print("b")
    println()
}

fun nonEmptyReversed() {
    for (i in (-3..0).reversed()) print(i)
    println()
}

fun main() {
    println(emptyReversed())
    emptyReversedAround()
    nonEmptyReversed()
}
