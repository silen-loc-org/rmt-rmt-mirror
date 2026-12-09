fun main() { val s = generateSequence(1) { it * 2 }.take(10).filter { it > 10 }.toList(); println(s); println(sequenceOf(3, 1, 2).sorted().joinToString()) }
