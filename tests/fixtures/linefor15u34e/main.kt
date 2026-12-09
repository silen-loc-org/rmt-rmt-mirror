// Row 15u34e: a `for` on one line with a `break`, a `continue` or a block body writes no extra line entry.
fun breakAt() { for (c in 5 downTo 1) { if (c == 3) break; println(c) } }
fun contAt() { for (c in 5 downTo 1) { if (c == 3) continue; println(c) } }
fun contElse() { for (c in 1..5) if (c == 3) continue else println(c) }
fun main() {
    breakAt()
    contAt()
    contElse()
}
