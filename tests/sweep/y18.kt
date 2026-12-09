// Ranges and progressions: step, downTo, until, reversed, Long and Char ranges, and extreme ends.
fun main() {
    println((1..10 step 3).toList())
    println((10 downTo 1 step 4).toList())
    println((0 until 5).reversed().toList())
    println(5.downTo(1).sumOf { it })
    println((1L..5L).map { it * 1_000_000_000L }.last())
    println(('a'..'f').filter { it != 'c' }.joinToString(""))
    println(('a'..'z' step 5).toList())
    println(('z' downTo 'u').count())
    println(IntRange(3, 7).contains(7) to (3 until 7).contains(7))
    println((1..4).last + (0 until 4).last)
    println(0..Int.MAX_VALUE step 1_000_000_000)
    println((Int.MAX_VALUE - 2..Int.MAX_VALUE).toList())
    println((Int.MIN_VALUE..Int.MIN_VALUE + 1).count())
    println((Long.MAX_VALUE - 1..Long.MAX_VALUE).count())
    println(0..0 == (0..0))
    println((5..1).isEmpty() && (5 downTo 1).count() == 5)
    val progressions = listOf(1..3, 4 until 6, 9 downTo 7)
    println(progressions.map { it.toList() })
    var sum = 0
    for (i in 0 until 1000 step 250) sum += i
    println(sum)
    println((1..3).reversed().zip(4..6).map { (a, b) -> a * b })
    println(Math.floorMod(-7, 3) in 0..2)
    println(IntRange.EMPTY.isEmpty())
}
