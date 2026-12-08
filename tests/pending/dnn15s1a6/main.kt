import java.util.concurrent.Callable
import java.util.concurrent.ExecutorService
import java.util.concurrent.Future
import java.util.concurrent.TimeUnit

fun <T> ExecutorService.a(tasks: MutableCollection<out Callable<T>>, timeout: Long, unit: TimeUnit): List<Future<T>> =
    invokeAll(tasks.map { Callable { it.call() } }, timeout, unit)

fun <T> ExecutorService.b(tasks: MutableCollection<out Callable<T>>, timeout: Long, unit: TimeUnit) =
    invokeAny(tasks.map { Callable { it.call() } }, timeout, unit)

fun <T> ExecutorService.c(tasks: MutableCollection<out Callable<T>>, timeout: Long, unit: TimeUnit) =
    invokeAll(tasks.map { Callable { it.call() } }, timeout, unit)

fun main() {}
