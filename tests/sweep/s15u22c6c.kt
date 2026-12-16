fun main() {
    val r: Any = 7.apply { }
    println(r)
    val w: Any = with(7) { this + 1 }
    println(w)
    val c: Any = 'a'.apply { }
    println(c)
    val n: Number = 3.apply { }
    println(n)
    val s: Any = with(4) { this * 2 }
    println(s.toString() + "!")
}
