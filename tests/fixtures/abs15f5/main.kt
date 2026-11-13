abstract class Named(val label: String) {
    abstract fun name(): String

    fun show(): String = "n $label"
}

class Dog : Named("dog") {
    override fun name(): String = "dog"
}

fun main() {
    println(Dog().name())
}
