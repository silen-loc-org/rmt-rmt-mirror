@JvmInline
value class Score(val points: Int)

fun main() {
    val s1 = Score(7)
    println(s1.equals(Score(7)))
    println(s1.equals(7))
    println(s1.hashCode())
    val o: Any = Score(3)
    println(s1.equals(o))
}
