class Holder {
    private var note: String = "a"
        set(value) {
            println("note $value")
            field = value
        }

    fun bump(words: String) {
        note = words
    }
}

fun main() {
    Holder().bump("w")
}
