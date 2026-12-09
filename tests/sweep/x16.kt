fun main() { var total = 0; val adds = listOf<(Int) -> Unit>({ total += it }, { total += it * 2 }); adds.forEach { it(3) }; println(total) }
