fun main() { println(generateSequence(1) { it * 2 }.take(5).toList()); println(sequenceOf(1, 2, 3).map { it + 1 }.sum()) }
