class Counter { var count = 0; private set; fun inc() { count++ } }
fun main() { val c = Counter(); c.inc(); c.inc(); println(c.count) }
