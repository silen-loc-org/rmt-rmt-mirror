open class O {
    open inner class In
}

class B : O() {
    inner class S : In()
}

fun main() {
    val b = B()
    val s = b.S()
    println(s.hashCode() != 0)
}
