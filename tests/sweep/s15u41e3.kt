class Account {
    var limit: Int = 0
    var total: Long = 0L
    var name: String = ""
}

class Holder(var acc: Account?)

class Gauge {
    var level: Int by kotlin.properties.Delegates.observable(0) { _, _, _ -> }
}

fun setLimit(maybe: Account?) {
    maybe?.limit = 3
}

fun setTotal(maybe: Account?) {
    maybe?.total = 9
}

fun setName(maybe: Account?, s: String) {
    maybe?.name = s
}

fun setLevel(g: Gauge?) {
    g?.level = 4
}

fun setViaProperty(h: Holder) {
    h.acc?.limit = 7
}

fun setViaLocal(): Int {
    var local: Account? = Account()
    local?.limit = 5
    return local?.limit ?: -1
}

fun main() {
    val a = Account()
    setLimit(a)
    setTotal(a)
    setName(a, "x")
    println(a.limit.toString() + " " + a.total + " " + a.name)
    setLimit(null)
    setTotal(null)
    setName(null, "y")
    setLevel(null)
    val g = Gauge()
    setLevel(g)
    println(g.level)
    setLevel(null)
    val h = Holder(null)
    setViaProperty(h)
    h.acc = a
    setViaProperty(h)
    println(a.limit)
    println(setViaLocal())
}
