var top: Int = 1
    private set

open class Base {
    var prot: Int = 2
        protected set
}

fun main() {
    top = 3
    println(top)
    println(Base().prot)
}
