class Account {
    var limit: Int = 0
    var total: Long = 0L
}

class Lazy2 {
    var level: Int by kotlin.properties.Delegates.observable(0) { _, _, _ -> }
}

fun compound(maybe: Account?) {
    maybe?.limit += 1
}

fun increment(maybe: Account?) {
    maybe?.limit++
}

fun delegated(d: Lazy2?) {
    d?.level = 4
}

fun main() {
    compound(Account())
    increment(null)
    delegated(Lazy2())
    println("ok")
}
