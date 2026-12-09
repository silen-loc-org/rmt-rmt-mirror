fun main() {
    val s: (String, Any?) -> String = { a, b -> a + b }
    println(s("a", 1))
    println(s("b", true))
    println(s("c", 2.5))
    println(s("d", "e"))
    val t: (String, Any?) -> String = String::plus
    println(t("a", 1))
    val u: (Int, Any?) -> Int = { x, _ -> x }
    println(u(7, 3L))
}
