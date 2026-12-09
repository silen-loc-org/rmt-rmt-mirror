fun main() {
    val seq = sequenceOf<Any>(1, "s", 3.5).filterIsInstance<Double>().toList()
    println(seq)
}
