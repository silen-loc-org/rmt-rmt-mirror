abstract class R {
    protected abstract fun body(): String
    protected open fun foot(): String = ""
    fun render(): String = body() + foot()
}
class S : R() {
    override fun body(): String = "b"
}
fun main() {
    println(S().render())
}
