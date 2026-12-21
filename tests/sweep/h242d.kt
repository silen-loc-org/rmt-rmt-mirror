fun countdown(from: Int, to: Int): List<Int> = (from downTo to).toList()

fun grade(score: Int): Char = when (score) {
    in 90..100 -> 'A'
    in 80 until 90 -> 'B'
    in 70 until 80 -> 'C'
    else -> 'F'
}

fun isInRange(x: Int, lo: Int, hi: Int): Boolean = x in lo..hi

class Schedule(val start: Int, val end: Int, val every: Int) {
    fun slots(): List<Int> = (start..end step every).toList()
    fun reversedSlots(): List<Int> = slots().reversed()
}

fun main() {
    println(countdown(5, 1))
    println((10 downTo 0 step 3).toList())
    println((0 until 10 step 4).toList())
    println((1..10).reversed().filter { it % 3 == 0 })
    println((1.0..2.0).contains(1.5))
    println("grades: " + listOf(95, 85, 72, 40).map { grade(it) }.joinToString(""))
    val letters = ('a'..'e').step(2).toList()
    println(letters)
    println(('a' until 'f').joinToString(""))

    var sum = 0
    for (i in 1..20 step 5) sum += i
    println("sum step: $sum")

    repeat(3) { i -> print("[$i]") }
    println()

    val n = 7
    println("n in range: ${n in 1..10} ${n !in 8..9}")
    println("downTo sum + count: " + ((5 downTo 1).sum() + (1..4).count()))
    println("progression last: ${(0..20 step 6).last} ${(0 until 20 step 6).last}")
    println("empty: ${(5..1).isEmpty()} ${IntRange.EMPTY.isEmpty()}")
    println("clamp: ${isInRange(0, 1, 9)} ${isInRange(9, 1, 9)} ${isInRange(10, 1, 9)}")

    val sched = Schedule(9, 17, 4)
    println("slots: ${sched.slots()} reversed: ${sched.reversedSlots()}")
    println("chars: " + ('z' downTo 'v').toList())
    println("long range: " + (1L..5L).map { it * it * 1000000000L }.last())
    val steps = IntProgression.fromClosedRange(10, 0, -5)
    println("steps: " + steps.toList())
    println("index of 4 in 2..20 step 2: ${(2..20 step 2).indexOf(4)}")
    for (i in 3 downTo 1) {
        for (j in i until 4) print("$i$j ")
    }
    println()
}
