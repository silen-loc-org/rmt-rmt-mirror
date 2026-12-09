fun main() { val list = (1..5).map { it * it }.filter { it % 2 == 1 }.reversed(); println(list); println(list.indices.last) }
