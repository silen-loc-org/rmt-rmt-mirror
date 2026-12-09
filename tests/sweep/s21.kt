enum class E { A, B, C }
fun main() { for (e in E.values()) print(e.name); println(""); println(E.valueOf("B").ordinal) }
