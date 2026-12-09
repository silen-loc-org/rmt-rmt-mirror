object Registry { private val items = mutableListOf<String>(); fun add(s: String) { items.add(s) }; fun size() = items.size }
fun main() { Registry.add("a"); Registry.add("b"); println(Registry.size()) }
