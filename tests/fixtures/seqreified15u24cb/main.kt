fun main() {
    val a = sequenceOf<Any>(1, "s", 3.5).filterIsInstance<Double>().count()
    val b = sequenceOf<Any>(1, "s").filterIsInstance<String>().toList()
    val s = sequenceOf<Any>(1, "s", 2.5).filterIsInstance<Double>().map { it * 2 }.toList()
    println(a)
    println(b)
    println(s)
}
