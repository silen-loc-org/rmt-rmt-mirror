class E(val id: Int) { override fun equals(other: Any?) = other is E && other.id == id; override fun hashCode() = id }
fun main() { println(E(1) == E(1)); println(setOf(E(1), E(1)).size) }
