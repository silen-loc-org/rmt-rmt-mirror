class St(val d: String) {
    init {
        require(d.none { it == '\r' || it == '\n' }) {
            "no CR"
        }
    }
}

fun a(n: Int) {
    require(n > 0) { "neg" }
}

fun g(d: String) {
    require(d.isEmpty()) { "x$d" }
}

fun k(d: String) {
    require(d.length > 0) { "x" }
    val z = 1
    println(z)
}

fun c(d: String) {
    check(d.none { it == 'a' }) { "x" }
}

fun w(d: String) = with(d.filter { it == 'a' }) { length }

fun main() {
    println(St("ok").d)
    a(1)
    g("")
    k("ab")
    c("b")
    println(w("aab"))
}
