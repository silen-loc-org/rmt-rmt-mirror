object Registry { private val names = mutableListOf<String>(); fun add(n: String): Registry { names.add(n); return this }; fun count() = names.size }
fun main() { Registry.add("a").add("b"); println(Registry.count()) }
