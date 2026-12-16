// maxByOrNull / minByOrNull over Int values: the lambda's erased R local is a Comparable box (row 15u19aaaa).
fun main() {
    val ordered = linkedMapOf("z" to 26, "a" to 1, "m" to 13)
    println(ordered.entries.maxByOrNull { it.value }?.key)
    println(ordered.entries.minByOrNull { it.value }?.key)
    val empty = mutableMapOf<String, Int>()
    println(empty.entries.maxByOrNull { it.value }?.key)
    val single = mapOf("only" to 7)
    println(single.entries.maxByOrNull { it.value }?.value)
    val big = (1..20).associateWith { (it * 37) % 11 }
    println(big.entries.maxByOrNull { it.value }?.key)
    println(big.entries.minByOrNull { it.value }?.key)
}
