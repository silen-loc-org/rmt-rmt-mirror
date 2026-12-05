class Decision(val value: Int) {
    companion object {
        fun from(text: String?): Decision = Decision(text?.length ?: 0)
    }
}

fun use(f: (String) -> Decision): Decision = f("abc")

fun main() {
    println(use(Decision.Companion::from).value)
}
