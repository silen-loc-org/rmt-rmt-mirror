fun t(s: String): String = s.let { it.trim() }

fun u(s: String): String = run { " $s ".trim() }

fun main() {
    println(t(" a "))
    println(u("b"))
}
