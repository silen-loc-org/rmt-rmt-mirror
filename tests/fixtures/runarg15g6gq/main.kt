class Req(val m: String, val b: String) {
    fun body(x: String) = Req(m, x)
}

class Resp(val s: Int)

fun clean(next: (Req) -> Resp): (Req) -> Resp = {
    next(it.run { Req(m, "").body(b) }).run {
        Resp(s + 1)
    }
}

fun main() {
    println(clean { Resp(it.b.length) }(Req("a", "bc")).s)
}
