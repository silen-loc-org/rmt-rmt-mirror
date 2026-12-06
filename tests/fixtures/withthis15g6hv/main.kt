package p

class A(val n: Int) {
    fun s() { with(this) { println(n) } }
}
