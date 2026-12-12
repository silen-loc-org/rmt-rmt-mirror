class Account {
    var limit: Int = 0
    var total: Long = 0L
    var name: String = ""
}

class Holder(var acc: Account?)

class Gauge {
    var level: Int by kotlin.properties.Delegates.observable(0) { _, _, _ -> }
}

fun setDelegated(g: Gauge?) {
    g?.level = 4
}

fun setParam(maybe: Account?) {
    maybe?.limit = 3
}

fun setLong(maybe: Account?) {
    maybe?.total = 9L
}

fun setString(maybe: Account?, s: String) {
    maybe?.name = s
}

fun setLocal() {
    var local: Account? = Account()
    local?.limit = 5
}

fun setProperty(h: Holder) {
    h.acc?.limit = 7
}

fun main() {
    setParam(null)
    setParam(Account())
    setLong(Account())
    setString(Account(), "x")
    setLocal()
    setProperty(Holder(null))
    setProperty(Holder(Account()))
    setDelegated(null)
    setDelegated(Gauge())
    println("ok")
}
