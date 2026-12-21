@Target(AnnotationTarget.CLASS, AnnotationTarget.FUNCTION, AnnotationTarget.TYPE)
@Retention(AnnotationRetention.RUNTIME)
annotation class Info

@Target(AnnotationTarget.CLASS)
@Retention(AnnotationRetention.BINARY)
annotation class Hidden

@Target(AnnotationTarget.CLASS, AnnotationTarget.PROPERTY)
@Retention(AnnotationRetention.SOURCE)
annotation class Source

@Info
class Shown

@Hidden
class Binary

@Source
class Dropped

fun main() {
    println(Shown::class.java.getAnnotation(Info::class.java) != null)
    println(Binary::class.java.getAnnotation(Hidden::class.java) != null)
    println(Dropped::class.java.getAnnotation(Source::class.java) == null)
    println(Info::class.java.getAnnotation(java.lang.annotation.Retention::class.java) != null)
    println(Info::class.java.getAnnotation(java.lang.annotation.Target::class.java))
    println(Info::class.java.getAnnotation(java.lang.annotation.Retention::class.java))
    println(Hidden::class.java.getAnnotation(java.lang.annotation.Retention::class.java) == null)
    println(Hidden::class.java.isAnnotation())
    println("ok")
}
