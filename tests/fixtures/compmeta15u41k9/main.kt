const val APP = "ledger"
const val MAJOR = 2

class Versioned(val name: String) {
    companion object {
        val label: String = "$APP $MAJOR"
        val plain: String = "plain"
        val count: Int = MAJOR + 1
    }
}

fun main() {
    println(Versioned.label)
    println(Versioned.plain)
    println(Versioned.count)
}
