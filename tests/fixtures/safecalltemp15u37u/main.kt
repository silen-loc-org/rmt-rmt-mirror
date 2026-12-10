// A safe call on an inline call's value, after an earlier inlined `forEach` used the slot: kotlinc keeps the value
// on the stack (`dup; ifnull`), with no temporary.
fun main() {
    val names = listOf("ada", "bob", "cy")
    val ages = listOf(36, 41, 19)
    val pairs = names.zip(ages)
    listOf(1).forEach { println(it) }
    val maxBy = pairs.maxByOrNull { it.second }?.first
    println(maxBy)
}
