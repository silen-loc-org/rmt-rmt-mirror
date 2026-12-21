// A local `abstract` class with an abstract member, and an anonymous object of it (row 15u37d4d1a). The class
// is `public static abstract` in `InnerClasses`; the object's metadata supertype is the plain local name, and
// the facade lists the abstract class (derived from kotlinc output, probe `abs1`).
fun main() {
    abstract class A(val k: Int) { abstract fun g(): Int; fun h() = k + g() }
    val a = object : A(1) { override fun g() = 5 }
    println(a.h())
}
