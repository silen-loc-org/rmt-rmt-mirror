import kotlin.properties.Delegates

var big: Long by Delegates.notNull()
var Long.wide: Long by Delegates.notNull()
val top: String by Delegates.notNull()
val Long.tag: String by Delegates.notNull()
private var Long.pv: Long by Delegates.notNull()
private var pt: Int by Delegates.notNull()
private val Int.pe: String by Delegates.notNull()

class Holder {
    fun use(): Long {
        5L.pv = 3L
        pt = 2
        return 5L.pv + pt
    }

    fun bad(): String {
        try {
            return 1.pe
        } catch (e: IllegalStateException) {
            return "ISE " + e.message
        }
    }
}

fun main() {
    try {
        println(big)
    } catch (e: IllegalStateException) {
        println("ISE " + e.message)
    }
    big = 5L
    println(big)
    5L.wide = 7L
    println(5L.wide)
    try {
        println(top)
    } catch (e: IllegalStateException) {
        println("ISE " + e.message)
    }
    try {
        println(4L.tag)
    } catch (e: IllegalStateException) {
        println("ISE " + e.message)
    }
    println(Holder().use())
    println(Holder().bad())
}
